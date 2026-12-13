import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.scalar.Scalar;

/** Lists instructions using an immediate: ImmUses.java <dec|0xhex> [more...]. Prints the address,
 *  the enclosing function and the instruction; use it to find the callers that load a string id. */
public class ImmUses extends GhidraScript {
    @Override
    public void run() throws Exception {
        java.util.Set<Long> want = new java.util.HashSet<>();
        for (String a : getScriptArgs()) want.add(Long.decode(a));
        Listing l = currentProgram.getListing();
        for (Instruction ins : l.getInstructions(true)) {
            for (int i = 0; i < ins.getNumOperands(); i++) {
                Object[] ops = ins.getOpObjects(i);
                for (Object o : ops) {
                    if (o instanceof Scalar s && want.contains(s.getUnsignedValue())) {
                        Function f = getFunctionContaining(ins.getAddress());
                        println(ins.getAddress() + " " + (f == null ? "?" : f.getName()) + "  " + ins);
                    }
                }
            }
        }
    }
}
