val PAIRS = mapOf(')' to '(', ']' to '[', '}' to '{')
val SIZES = mapOf("a" to 1, "b" to 2)
val LONGS = mapOf("a" to 5L)

fun ne(c: Char, open: Char): Boolean {
    if (open != PAIRS[c]) return true
    return false
}

fun eq(c: Char, open: Char): Boolean {
    if (open == PAIRS[c]) return true
    return false
}

fun neValue(c: Char, open: Char): Boolean = open != PAIRS[c]

fun eqValue(c: Char, open: Char): Boolean = open == PAIRS[c]

fun intNe(k: String, n: Int): Boolean {
    if (n != SIZES[k]) return true
    return false
}

fun intEq(k: String, n: Int): Boolean = n == SIZES[k]

fun longEq(k: String, n: Long): Boolean {
    if (n == LONGS[k]) return true
    return false
}

fun litEq(c: Char): Boolean {
    if (PAIRS[c] == '(') return true
    return false
}

fun litNe(c: Char): Boolean = PAIRS[c] != ')'

fun main() {
    println(ne(')', '('))
    println(eq(')', '('))
    println(neValue(']', '('))
    println(eqValue(']', '['))
    println(intNe("a", 1))
    println(intEq("c", 1))
    println(longEq("a", 5L))
    println(litEq('x'))
    println(litNe(')'))
}
