// Row 15u34: `when` over a Char with ranges and constants, over a Long with a range, and a Char step.
fun grade(c: Char): String {
    return when (c) {
        in 'a'..'f' -> "low"
        in 'g'..'p' -> "mid"
        else -> "high"
    }
}

fun vowel(c: Char): Int = when (c) {
    'a', 'e', 'i', 'o', 'u' -> 1
    else -> 0
}

fun mixed(c: Char): Int {
    val k = when (c) {
        'x', 'y' -> 10
        in 'a'..'c' -> 20
        !in 'm'..'p' -> 30
        else -> 40
    }
    val after = k + 1
    return after
}

fun bucket(n: Long): String {
    val s = when (n) {
        in 1L..5L -> "small"
        in 6L..9L -> "mid"
        else -> "big"
    }
    return s
}

fun main() {
    println(grade('m'))
    println(grade('b'))
    println(grade('z'))
    println(vowel('e') + vowel('x'))
    println(mixed('y'))
    println(mixed('b'))
    println(mixed('n'))
    println(mixed('q'))
    println(bucket(3L))
    println(bucket(7L))
    println(bucket(0L))
    for (ch in 'a'..'e' step 2) {
        print(ch)
    }
    println("")
}
