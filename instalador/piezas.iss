// Las piezas que necesita AniSub: elegirlas, descargarlas y enseñar cómo va.
// Quien instala es la propia app (AniSub.exe --instalar): comprueba firmas y huellas.

type
  TEstado = record
    Leido, Ffmpeg, Voz, Ollama: Boolean;
    FfmpegMb, VozMb, OllamaMb, HerramientasMb, ModelosMb: Integer;
    Opciones, Modelos: TArrayOfString;
  end;

var
  Hay: TEstado;
  Descargando: TOutputProgressWizardPage;
  Elegir: TWizardPage;
  Propio: TInputFileWizardPage;
  Lista: TNewCheckListBox;
  Nota, Total: TNewStaticText;
  FilaFfmpeg, FilaVoz, FilaOllama, FilaModelo, FilaPropio, FilaNinguno: Integer;
  Parar: TNewButton;
  Fallos: String;
  Reiniciar: Boolean;

function Trozo(S: String; N: Integer): String;
var
  I: Integer;
begin
  for I := 1 to N do
    if Pos('|', S) > 0 then
      Delete(S, 1, Pos('|', S))
    else
      S := '';
  if Pos('|', S) > 0 then
    S := Copy(S, 1, Pos('|', S) - 1);
  Result := S;
end;

function Peso(Mb: Integer): String;
begin
  if Mb >= 1000 then
    Result := Format('%d,%d GB', [Mb / 1000, (Mb mod 1000) / 100])
  else
    Result := Format('%d MB', [Mb]);
end;

procedure Anadir(var A: TArrayOfString; S: String);
begin
  SetArrayLength(A, GetArrayLength(A) + 1);
  A[GetArrayLength(A) - 1] := S;
end;

function LeerEstado(Exe: String): TEstado;
var
  Salida: TExecOutput;
  Codigo, I: Integer;
  K, V: String;
begin
  try
    if not ExecAndCaptureOutput(Exe, '--estado', '', SW_HIDE, ewWaitUntilTerminated, Codigo, Salida) then
      Exit;
  except
    Log(GetExceptionMessage);
    Exit;
  end;
  for I := 0 to GetArrayLength(Salida.StdOut) - 1 do begin
    V := Salida.StdOut[I];
    K := Copy(V, 1, Pos('=', V) - 1);
    Delete(V, 1, Pos('=', V));
    case K of
      'ffmpeg': begin Result.Ffmpeg := V = '1'; Result.Leido := True; end;
      'voz': Result.Voz := V = '1';
      'ollama': Result.Ollama := V = '1';
      'ffmpeg_mb': Result.FfmpegMb := StrToIntDef(V, 0);
      'voz_mb': Result.VozMb := StrToIntDef(V, 0);
      'ollama_mb': Result.OllamaMb := StrToIntDef(V, 0);
      'herramientas_mb': Result.HerramientasMb := StrToIntDef(V, 0);
      'opcion': Anadir(Result.Opciones, V);
      'modelo': begin
        Anadir(Result.Modelos, V);
        Result.ModelosMb := Result.ModelosMb + StrToIntDef(Trozo(V, 1), 0);
      end;
    end;
  end;
end;

function TieneModelo(Nombre: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 0 to GetArrayLength(Hay.Modelos) - 1 do
    if Trozo(Hay.Modelos[I], 0) = Nombre then
      Result := True;
end;

function QuiereModelo: Integer;
var
  I: Integer;
begin
  Result := -1;
  for I := 0 to GetArrayLength(Hay.Opciones) - 1 do
    if Lista.Checked[FilaModelo + I] then
      Result := I;
end;

function QuierePropio: Boolean;
begin
  Result := (FilaPropio > 0) and Lista.Checked[FilaPropio];
end;

// Lo que habrá que descargar, en MB.
function PorBajar: Integer;
var
  M: Integer;
begin
  Result := 0;
  if not Hay.Ffmpeg and Lista.Checked[FilaFfmpeg] then Result := Result + Hay.FfmpegMb;
  if not Hay.Voz and Lista.Checked[FilaVoz] then Result := Result + Hay.VozMb;
  if not Hay.Ollama and Lista.Checked[FilaOllama] then Result := Result + Hay.OllamaMb;
  M := QuiereModelo;
  if (M >= 0) and not TieneModelo(Trozo(Hay.Opciones[M], 0)) then
    Result := Result + StrToIntDef(Trozo(Hay.Opciones[M], 2), 0);
end;

function LibreMb: Integer;
var
  Libre, Todo: Int64;
begin
  Result := 0;
  if GetSpaceOnDisk64(ExpandConstant('{localappdata}'), Libre, Todo) then
    Result := Libre / 1000000;
end;

procedure AlElegir(Sender: TObject);
var
  M: Integer;
begin
  M := QuiereModelo;
  if M >= 0 then
    Nota.Caption := Trozo(Hay.Opciones[M], 1) + ': ' + Trozo(Hay.Opciones[M], 4)
  else if QuierePropio then
    Nota.Caption := 'En la página siguiente eliges tu archivo .gguf y, si lo tienes, su Modelfile.'
  else if GetArrayLength(Hay.Modelos) > 0 then
    Nota.Caption := 'AniSub usará uno de los modelos que ya tienes. Se cambia cuando quieras en Motor.'
  else
    Nota.Caption := 'Sin un modelo AniSub no puede traducir. Podrás descargarlo luego en Motor.';
  if PorBajar = 0 then
    Total.Caption := 'No hay que descargar nada.'
  else
    Total.Caption := Format('Se descargarán %s. Tienes %s libres.', [Peso(PorBajar), Peso(LibreMb)]);
end;

function Fila(Titulo: String; Mb: Integer; Tiene: Boolean): Integer;
var
  Lado: String;
begin
  if Tiene then Lado := 'ya lo tienes' else Lado := Peso(Mb);
  Result := Lista.AddCheckBox(Titulo, Lado, 0, True, not Tiene, False, True, nil);
end;

procedure CrearPaginaPiezas;
var
  I, N: Integer;
  Nombre, Lado: String;
  Ninguno: String;
begin
  Elegir := CreateCustomPage(wpSelectDir, 'Lo que AniSub necesita', 'Deja marcado lo que quieras que se instale ahora. Todo es gratis y se queda en tu PC.');
  Lista := TNewCheckListBox.Create(Elegir);
  Lista.Parent := Elegir.Surface;
  Lista.Width := Elegir.SurfaceWidth;
  Lista.Height := Elegir.SurfaceHeight - ScaleY(76);
  Lista.Anchors := [akLeft, akTop, akRight, akBottom];
  Lista.BorderStyle := bsNone;
  Lista.ShowLines := False;
  Lista.MinItemHeight := ScaleY(21);
  Lista.OnClickCheck := @AlElegir;

  FilaFfmpeg := Fila('ffmpeg: lee los videos y saca sus subtítulos', Hay.FfmpegMb, Hay.Ffmpeg);
  FilaVoz := Fila('Reconocedor de voz: para videos que no traen subtítulos', Hay.VozMb, Hay.Voz);
  FilaOllama := Fila('Ollama: el programa que hace funcionar al traductor', Hay.OllamaMb, Hay.Ollama);

  Lista.AddGroup('El modelo que traduce', '', 0, nil);
  FilaModelo := FilaOllama + 2;
  N := GetArrayLength(Hay.Opciones);
  for I := 0 to N - 1 do begin
    Nombre := Trozo(Hay.Opciones[I], 1);
    if Trozo(Hay.Opciones[I], 3) = '1' then
      Nombre := Nombre + ' (el recomendado para tu PC)';
    if TieneModelo(Trozo(Hay.Opciones[I], 0)) then
      Lado := 'ya lo tienes'
    else
      Lado := Peso(StrToIntDef(Trozo(Hay.Opciones[I], 2), 0));
    Lista.AddRadioButton(Nombre, Lado, 1, (GetArrayLength(Hay.Modelos) = 0) and (Trozo(Hay.Opciones[I], 3) = '1'), True, nil);
  end;
  FilaPropio := Lista.AddRadioButton('Usar mi propio modelo (.gguf)', '', 1, False, True, nil);
  if GetArrayLength(Hay.Modelos) > 0 then
    Ninguno := 'Dejar los modelos que ya tengo'
  else
    Ninguno := 'Ninguno por ahora';
  FilaNinguno := Lista.AddRadioButton(Ninguno, '', 1, GetArrayLength(Hay.Modelos) > 0, True, nil);

  Nota := TNewStaticText.Create(Elegir);
  Nota.Parent := Elegir.Surface;
  Nota.AutoSize := False;
  Nota.WordWrap := True;
  Nota.SetBounds(0, Lista.Height + ScaleY(8), Elegir.SurfaceWidth, ScaleY(36));
  Nota.Anchors := [akLeft, akRight, akBottom];

  Total := TNewStaticText.Create(Elegir);
  Total.Parent := Elegir.Surface;
  Total.AutoSize := False;
  Total.Font.Style := [fsBold];
  Total.SetBounds(0, Elegir.SurfaceHeight - ScaleY(24), Elegir.SurfaceWidth, ScaleY(20));
  Total.Anchors := [akLeft, akRight, akBottom];

  Propio := CreateInputFilePage(Elegir.ID, 'Tu propio modelo', '¿Dónde está el archivo?', 'AniSub lo registra en Ollama por ti. El Modelfile es opcional: si no lo tienes, déjalo vacío.');
  Propio.Add('Modelo (.gguf):', 'Modelos (*.gguf)|*.gguf', '.gguf');
  Propio.Add('Modelfile (opcional):', 'Todos los archivos (*.*)|*.*', '');
  AlElegir(nil);
end;

procedure AlParar(Sender: TObject);
begin
  if MsgBox('¿Parar la descarga?' + #13#10#13#10 + 'AniSub quedará instalado y podrás bajar lo que falte en su pantalla Motor.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then begin
    Parar.Enabled := False;
    SaveStringToFile(ExpandConstant('{tmp}\parar.txt'), 'x', False);
  end;
end;

procedure InitializeWizard;
begin
  ExtractTemporaryFile('AniSub.exe');
  Hay := LeerEstado(ExpandConstant('{tmp}\AniSub.exe'));
  if Hay.Leido then
    CrearPaginaPiezas;
  Descargando := CreateOutputProgressPage('Preparando AniSub', 'Esto puede tardar, según tu internet. Puedes seguir usando el PC.');
  Parar := TNewButton.Create(Descargando);
  Parar.Parent := Descargando.Surface;
  Parar.Caption := 'Parar la descarga';
  Parar.Width := WizardForm.CalculateButtonWidth([Parar.Caption]);
  Parar.Height := WizardForm.NextButton.Height;
  Parar.Top := Descargando.ProgressBar.Top + ScaleY(48);
  Parar.OnClick := @AlParar;
end;

function ShouldSkipPage(Pagina: Integer): Boolean;
begin
  Result := Hay.Leido and (Pagina = Propio.ID) and not QuierePropio;
end;

function NextButtonClick(Pagina: Integer): Boolean;
begin
  Result := True;
  if not Hay.Leido then
    Exit;
  if Pagina = Elegir.ID then begin
    if ((QuiereModelo >= 0) or QuierePropio) and not Lista.Checked[FilaOllama] then begin
      MsgBox('El modelo necesita Ollama. Marca Ollama o elige «Ninguno por ahora».', mbInformation, MB_OK);
      Result := False;
    end else if (PorBajar > 0) and (PorBajar * 2 > LibreMb) then
      // Al instalar hace falta sitio para lo descargado y para lo ya descomprimido.
      Result := MsgBox(Format('Quizá no quepa: conviene tener unos %s libres y hay %s.' + #13#10#13#10 + '¿Seguir de todos modos?', [Peso(PorBajar * 2), Peso(LibreMb)]), mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
  end else if Pagina = Propio.ID then begin
    if not FileExists(Propio.Values[0]) then begin
      MsgBox('Elige el archivo .gguf de tu modelo.', mbInformation, MB_OK);
      Result := False;
    end;
  end;
end;

// Lo marcado, como lo entiende la app. En silencio manda /PIEZAS=ffmpeg,voz,ollama,modelo=…
function Pedido: String;
begin
  Result := '';
  if WizardSilent then begin
    Result := ExpandConstant('{param:PIEZAS|}');
    Exit;
  end;
  if not Hay.Leido then
    Exit;
  if Lista.Checked[FilaFfmpeg] and not Hay.Ffmpeg then Result := Result + ',ffmpeg';
  if Lista.Checked[FilaVoz] and not Hay.Voz then Result := Result + ',voz';
  if Lista.Checked[FilaOllama] and not Hay.Ollama then Result := Result + ',ollama';
  if QuiereModelo >= 0 then Result := Result + ',modelo=' + Trozo(Hay.Opciones[QuiereModelo], 0);
  Delete(Result, 1, 1);
end;

// El resumen de antes de instalar, con lo que se va a descargar.
function UpdateReadyMemo(Espacio, Linea, Usuario, Carpeta, Tipo, Componentes, Grupo, Tareas: String): String;
var
  L: String;
  M: Integer;
begin
  Result := Carpeta;
  if Tareas <> '' then
    Result := Result + Linea + Linea + Tareas;
  if not Hay.Leido then
    Exit;
  if not Hay.Ffmpeg and Lista.Checked[FilaFfmpeg] then L := L + Linea + Espacio + 'ffmpeg (' + Peso(Hay.FfmpegMb) + ')';
  if not Hay.Voz and Lista.Checked[FilaVoz] then L := L + Linea + Espacio + 'Reconocedor de voz (' + Peso(Hay.VozMb) + ')';
  if not Hay.Ollama and Lista.Checked[FilaOllama] then L := L + Linea + Espacio + 'Ollama (' + Peso(Hay.OllamaMb) + ')';
  M := QuiereModelo;
  if (M >= 0) and not TieneModelo(Trozo(Hay.Opciones[M], 0)) then
    L := L + Linea + Espacio + Trozo(Hay.Opciones[M], 1) + ' (' + Peso(StrToIntDef(Trozo(Hay.Opciones[M], 2), 0)) + ')';
  if L = '' then
    L := Linea + Espacio + 'Nada';
  Result := Result + Linea + Linea + 'Se descargará de internet:' + L;
  if QuierePropio then
    Result := Result + Linea + Linea + 'Tu modelo:' + Linea + Espacio + Propio.Values[0];
end;

procedure InstalarPiezas;
var
  Avisos, Ordenes, L: String;
  Lineas: TArrayOfString;
  Codigo, I, Visto, Vuelta, Ausente: Integer;
  Fin: Boolean;
begin
  Ordenes := Pedido;
  if (Ordenes = '') and not (not WizardSilent and Hay.Leido and QuierePropio) then
    Exit;
  Avisos := ExpandConstant('{tmp}\avisos.txt');
  Ordenes := '--instalar "' + Ordenes + '" --avisos "' + Avisos + '" --cancelar "' + ExpandConstant('{tmp}\parar.txt') + '"';
  if not WizardSilent and QuierePropio then begin
    Ordenes := Ordenes + ' --gguf "' + Propio.Values[0] + '"';
    if Propio.Values[1] <> '' then
      Ordenes := Ordenes + ' --modelfile "' + Propio.Values[1] + '"';
  end;
  Descargando.SetText('Empezando…', '');
  Descargando.SetProgress(0, 1000);
  Descargando.Show;
  try
    if not Exec(ExpandConstant('{app}\AniSub.exe'), Ordenes, '', SW_HIDE, ewNoWait, Codigo) then begin
      Fallos := SysErrorMessage(Codigo);
      Exit;
    end;
    Visto := 0;
    Vuelta := 0;
    Ausente := 0;
    Fin := False;
    while not Fin do begin
      Sleep(60);
      Vuelta := Vuelta + 1;
      if (Vuelta mod 5 = 0) and LoadStringsFromLockedFile(Avisos, Lineas) then begin
        for I := Visto to GetArrayLength(Lineas) - 1 do begin
          L := Lineas[I];
          Log(L);
          case Trozo(L, 0) of
            'P': begin
              Descargando.SetText(Trozo(L, 2), '');
              if StrToIntDef(Trozo(L, 1), -1) >= 0 then
                Descargando.SetProgress(StrToInt(Trozo(L, 1)), 1000);
            end;
            'E': Fallos := Fallos + #13#10 + '•  ' + Trozo(L, 1);
            'R': Reiniciar := True;
            'F': Fin := True;
          end;
        end;
        Visto := GetArrayLength(Lineas);
      end;
      // Si la app se ha cerrado sin despedirse, no hay que esperarla para siempre.
      if CheckForMutexes('AniSub-instalando') then
        Ausente := 0
      else
        Ausente := Ausente + 1;
      if not Fin and (Ausente > 150) then begin
        Fallos := Fallos + #13#10 + '•  La descarga se interrumpió.';
        Fin := True;
      end;
      // Deja que la ventana responda.
      Descargando.SetProgress(Descargando.ProgressBar.Position, Descargando.ProgressBar.Max);
    end;
  finally
    Descargando.Hide;
  end;
  if FileExists(ExpandConstant('{tmp}\parar.txt')) then
    Fallos := Fallos + #13#10 + '•  Paraste la descarga antes de terminar.';
end;

procedure CurStepChanged(Paso: TSetupStep);
begin
  if Paso = ssPostInstall then
    InstalarPiezas;
end;

procedure CurPageChanged(Pagina: Integer);
begin
  // Lo que hay que hacer va primero: si la lista es larga, el final del texto no se ve.
  if (Pagina = wpFinished) and Reiniciar then begin
    WizardForm.FinishedHeadingLabel.Caption := 'Falta reiniciar el PC';
    WizardForm.FinishedLabel.Caption := 'Reinicia el PC, abre AniSub y termina en su pantalla Motor.' + #13#10 + Fallos;
  end else if (Pagina = wpFinished) and (Fallos <> '') then begin
    WizardForm.FinishedHeadingLabel.Caption := 'AniSub está instalado, pero falta algo';
    WizardForm.FinishedLabel.Caption := 'Abre AniSub y termina de instalarlo en su pantalla Motor.' + #13#10 + Fallos;
  end;
end;
