import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.listing.*;

/** Lists the call sites of the function at an address: Callers.java <addr>. */
public class Callers extends GhidraScript {
    @Override
    public void run() throws Exception {
        Address target = toAddr(getScriptArgs()[0]);
        for (Reference r : getReferencesTo(target)) {
            Function f = getFunctionContaining(r.getFromAddress());
            println(r.getFromAddress() + " " + r.getReferenceType() + " in "
                + (f == null ? "(none)" : f.getName() + "@" + f.getEntryPoint()));
        }
    }
}
