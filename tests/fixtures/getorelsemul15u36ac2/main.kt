// Row 15u36ac2: `acc[i] = acc.getOrElse(i - 1) { 1L } * 5L` (the `z27` shape). The `getOrElse` expansion's `nop` stays
// before the operand's `ldc2_w`, which is marked again after it (`line 4` at the `nop`, then at `ldc2_w`), and the
// `goto` of its `if` jumps past that `nop`. Derived from kotlinc output (probe `Qa`).
fun main() {
    val acc = LongArray(3)
    val i = 1
    acc[i] = acc.getOrElse(i - 1) { 1L } * 5L
    println(acc.toList())
}
