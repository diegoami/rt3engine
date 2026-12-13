import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.scalar.Scalar;

/** Lists the instructions with a memory operand displacement equal to each
 *  given value (hex, e.g. 0xcf), grouped by containing function: a cheap
 *  cross-reference for a structure field when the type is not recovered. */
public class FieldRefs extends GhidraScript {
    @Override
    public void run() throws Exception {
        java.util.Set<Long> want = new java.util.HashSet<>();
        for (String a : getScriptArgs()) want.add(Long.decode(a));
        java.util.Map<String, java.util.List<String>> byFunction = new java.util.TreeMap<>();
        InstructionIterator it = currentProgram.getListing().getInstructions(true);
        while (it.hasNext()) {
            Instruction ins = it.next();
            for (int op = 0; op < ins.getNumOperands(); op++) {
                // A displacement shows up as a scalar inside a dynamic operand.
                for (Object o : ins.getOpObjects(op)) {
                    if (o instanceof Scalar s && want.contains(s.getUnsignedValue())
                            && ins.getOperandRefType(op).isData()) {
                        Function f = getFunctionContaining(ins.getAddress());
                        String key = f == null ? "(none)" : f.getName() + "@" + f.getEntryPoint();
                        byFunction.computeIfAbsent(key, k -> new java.util.ArrayList<>())
                            .add(ins.getAddress() + " " + ins);
                    }
                }
            }
        }
        for (var e : byFunction.entrySet()) {
            println("FN " + e.getKey() + " (" + e.getValue().size() + ")");
            for (String line : e.getValue()) println("   " + line);
        }
    }
}
