// `else value` at the end of a line, before a `fun` on the next line: `value` is a parameter, not the `value`
// modifier of a local declaration (the else branch was an empty block, row 15u35e).
fun clamp(value: Int): Int = if (value < 0) 0 else value

fun main() {
    println(clamp(-3))
    println(clamp(4))
}
