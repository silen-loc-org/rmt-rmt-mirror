// Row 15u34: `when` over a Char with ranges and constants, a `when` over a Long with a range, and a
// Char progression with a step, in one program.
fun category(c: Char): String = when (c) {
    in 'a'..'f' -> "low"
    in 'g'..'p' -> "mid"
    else -> "high"
}

fun vowel(c: Char): Int = when (c) {
    'a', 'e', 'i', 'o', 'u' -> 1
    else -> 0
}

fun bucket(n: Long): String = when (n) {
    in 1L..5L -> "small"
    else -> "other"
}

fun main() {
    println(category('m'))
    println(category('b'))
    println(category('z'))
    println(vowel('e') + vowel('x'))
    println(bucket(3L))
    println(bucket(9L))
    for (ch in 'a'..'e' step 2) print(ch)
    println("")
}
