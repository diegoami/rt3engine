import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;

import java.io.BufferedReader;
import java.io.FileReader;

/** For each address in a file (one hexadecimal token per line) prints the
 *  function that contains it: Contains.java <address-file>. A line is
 *  `<address> <entry> <body bytes> <name>` or `<address> NONE` when no
 *  function holds it (padding, data, or code the analysis did not split). */
public class Contains extends GhidraScript {
    @Override
    public void run() throws Exception {
        try (BufferedReader r = new BufferedReader(new FileReader(getScriptArgs()[0]))) {
            String line;
            while ((line = r.readLine()) != null) {
                line = line.trim();
                if (line.isEmpty()) continue;
                Address a = toAddr(line);
                Function f = getFunctionContaining(a);
                println(f == null ? line + " NONE"
                    : line + " " + f.getEntryPoint() + " " + f.getBody().getNumAddresses() + " " + f.getName());
            }
        }
    }
}
