// A `when` over a `Char` expression read in place (a property, an indexed `String`): kotlinc switches on the stacked value.
data class Tok(val c: Char, val n: Int)

fun weight(t: Tok): Int =
    when (t.c) {
        '+' -> t.n + 1
        '-' -> t.n - 1
        '*' -> t.n * 2
        else -> -1
    }

fun kind(s: String, i: Int): String =
    when (s[i]) {
        'a', 'e', 'i' -> "vowel"
        'x' -> "ex"
        else -> "other"
    }

fun main() {
    val toks = listOf(Tok('+', 3), Tok('-', 3), Tok('*', 3), Tok('?', 3))
    for (t in toks) println(weight(t))
    println(kind("axe", 0))
    println(kind("axe", 1))
    println(kind("axe", 2))
}
