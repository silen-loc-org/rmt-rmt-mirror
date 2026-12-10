// Row 15u36ac: an inlined `let` whose value is an operand (`i.let { 1L } * 5L`): its end `nop` is kept, and the constant
// after it is marked with the call's line again (`ldc2_w`, `lmul`). Derived from kotlinc output.
fun main() {
    val i = 1
    val y = i.let { 1L } * 5L
    println(y)
}
