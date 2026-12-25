// Al desinstalar se pregunta qué más quitar. Lo que cuesta recuperar (Ollama, sus modelos y lo
// tuyo de AniSub) viene sin marcar, y en silencio no se toca.

var
  Quitar: String;

function ListaDeModelos(E: TEstado): String;
var
  I: Integer;
begin
  Result := '';
  for I := 0 to GetArrayLength(E.Modelos) - 1 do
    Result := Result + #13#10 + '•  ' + Trozo(E.Modelos[I], 0) + '  (' + Peso(StrToIntDef(Trozo(E.Modelos[I], 1), 0)) + ')';
end;

function Texto(F: TSetupForm; S: String; var Y: Integer; Alto: Integer; Negrita: Boolean): TNewStaticText;
begin
  Result := TNewStaticText.Create(F);
  Result.Parent := F;
  Result.AutoSize := False;
  Result.WordWrap := True;
  Result.Caption := S;
  if Negrita then
    Result.Font.Style := [fsBold];
  Result.SetBounds(ScaleX(20), Y, F.ClientWidth - ScaleX(40), ScaleY(Alto));
  Y := Y + ScaleY(Alto + 6);
end;

function InitializeUninstall: Boolean;
var
  E: TEstado;
  F: TSetupForm;
  Y, N: Integer;
  Herramientas, Mio: TNewCheckBox;
  Dejar, Borrar: TNewRadioButton;
  Si, No: TNewButton;
begin
  Result := True;
  Quitar := '';
  if UninstallSilent then
    Exit;
  E := LeerEstado(ExpandConstant('{app}\AniSub.exe'));
  if not E.Leido then
    Exit;
  N := GetArrayLength(E.Modelos);
  F := CreateCustomForm(ScaleX(440), ScaleY(400), False, True);
  try
    F.Caption := 'Desinstalar AniSub';
    Y := ScaleY(18);
    Texto(F, '¿Qué quieres quitar además de AniSub?', Y, 18, True);
    Texto(F, 'Tus videos y los subtítulos que hayas exportado no se tocan.', Y, 24, False);

    Herramientas := TNewCheckBox.Create(F);
    Herramientas.Parent := F;
    Herramientas.SetBounds(ScaleX(20), Y, F.ClientWidth - ScaleX(40), ScaleY(20));
    Herramientas.Caption := 'ffmpeg y el reconocedor de voz que descargó AniSub (' + Peso(E.HerramientasMb) + ')';
    Herramientas.Checked := E.HerramientasMb > 0;
    Herramientas.Enabled := E.HerramientasMb > 0;
    if E.HerramientasMb = 0 then
      Herramientas.Caption := 'ffmpeg y el reconocedor de voz (AniSub no los descargó)';
    Y := Y + ScaleY(26);

    Mio := TNewCheckBox.Create(F);
    Mio.Parent := F;
    Mio.SetBounds(ScaleX(20), Y, F.ClientWidth - ScaleX(40), ScaleY(20));
    Mio.Caption := 'Mis plantillas, glosarios, ajustes y traducciones guardadas';
    Y := Y + ScaleY(38);

    Dejar := nil;
    Borrar := nil;
    if E.Ollama then begin
      Texto(F, 'Ollama', Y, 18, True);
      Dejar := TNewRadioButton.Create(F);
      Dejar.Parent := F;
      Dejar.SetBounds(ScaleX(20), Y, F.ClientWidth - ScaleX(40), ScaleY(20));
      Dejar.Caption := 'Dejarlo como está';
      Dejar.Checked := True;
      Y := Y + ScaleY(22);
      Texto(F, 'Elige esto si lo usas en otros programas o proyectos.', Y, 18, False).Left := ScaleX(40);
      Borrar := TNewRadioButton.Create(F);
      Borrar.Parent := F;
      Borrar.SetBounds(ScaleX(20), Y, F.ClientWidth - ScaleX(40), ScaleY(20));
      Borrar.Caption := 'Desinstalarlo y borrar todos sus modelos y archivos (' + Peso(E.ModelosMb) + ')';
      Y := Y + ScaleY(22);
      if N > 0 then
        Texto(F, 'Se borrarían también los que no son de AniSub:' + ListaDeModelos(E), Y, 18 + 16 * N, False).Left := ScaleX(40);
    end;

    Y := Y + ScaleY(12);
    F.ClientHeight := Y + ScaleY(23 + 18);
    No := TNewButton.Create(F);
    No.Parent := F;
    No.Caption := 'Cancelar';
    No.ModalResult := mrCancel;
    No.Cancel := True;
    Si := TNewButton.Create(F);
    Si.Parent := F;
    Si.Caption := 'Desinstalar';
    Si.ModalResult := mrOk;
    N := F.CalculateButtonWidth([Si.Caption, No.Caption]);
    No.SetBounds(F.ClientWidth - ScaleX(20) - N, Y, N, ScaleY(23));
    Si.SetBounds(No.Left - ScaleX(8) - N, Y, N, ScaleY(23));
    F.ActiveControl := No;

    Result := False;
    while F.ShowModal = mrOk do begin
      if Herramientas.Checked then Quitar := 'herramientas';
      if Mio.Checked then Quitar := Quitar + ',datos';
      if (Borrar <> nil) and Borrar.Checked then begin
        if MsgBox('Se van a borrar Ollama y todos sus modelos:' + #13#10 + ListaDeModelos(E) + #13#10#13#10 + 'Cualquier otro programa o proyecto que los use dejará de funcionar, y no se puede deshacer.' + #13#10#13#10 + '¿Borrar Ollama?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) <> IDYES then begin
          // Se vuelve a las opciones, con Ollama a salvo.
          Quitar := '';
          Dejar.Checked := True;
          Continue;
        end;
        Quitar := Quitar + ',ollama';
      end;
      Result := True;
      Break;
    end;
  finally
    F.Free;
  end;
end;

procedure CurUninstallStepChanged(Paso: TUninstallStep);
var
  Salida: TExecOutput;
  Codigo, I: Integer;
  Mal: String;
begin
  // Antes de borrar el programa, que es quien sabe quitar lo demás.
  if (Paso <> usUninstall) or (Quitar = '') then
    Exit;
  if Pos('ollama', Quitar) > 0 then
    UninstallProgressForm.StatusLabel.Caption := 'Quitando Ollama y sus modelos…'
  else
    UninstallProgressForm.StatusLabel.Caption := 'Quitando lo que elegiste…';
  UninstallProgressForm.Update;
  try
    ExecAndCaptureOutput(ExpandConstant('{app}\AniSub.exe'), '--quitar "' + Quitar + '"', '', SW_HIDE, ewWaitUntilTerminated, Codigo, Salida);
  except
    Mal := #13#10 + GetExceptionMessage;
  end;
  for I := 0 to GetArrayLength(Salida.StdOut) - 1 do
    if Trozo(Salida.StdOut[I], 0) = 'E' then
      Mal := Mal + #13#10 + '•  ' + Trozo(Salida.StdOut[I], 1);
  if Mal <> '' then
    MsgBox('Algo no se pudo quitar:' + #13#10 + Mal, mbError, MB_OK);
end;
