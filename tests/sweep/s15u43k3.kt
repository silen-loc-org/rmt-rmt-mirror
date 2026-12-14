// `==` and `!=` of a nullable box (`Char?`, `Int?`, `Long?` from a `Map` get) against a primitive: a null key
// is never equal, a present key compares its value, in `if` conditions and as Boolean values.
val PAIRS = mapOf(')' to '(', ']' to '[', '}' to '{')
val SIZES = mapOf("a" to 1, "b" to 2)
val LONGS = mapOf("a" to 5L)

fun charNe(c: Char, open: Char): String {
    if (open != PAIRS[c]) return "ne-true"
    return "ne-false"
}

fun charEq(c: Char, open: Char): String = if (open == PAIRS[c]) "eq-true" else "eq-false"

fun charLitEq(c: Char): Boolean {
    if (PAIRS[c] == '(') return true
    return false
}

fun charLitNe(c: Char): Boolean = PAIRS[c] != ')'

fun charLitLeft(c: Char): Boolean = '(' != PAIRS[c]

fun charLocal(c: Char, open: Char): Boolean {
    val x: Char? = PAIRS[c]
    return x != open
}

fun charParam(c: Char?, open: Char): Boolean = c == open

fun intNe(k: String, n: Int): Boolean {
    if (n != SIZES[k]) return true
    return false
}

fun intEq(k: String, n: Int): Boolean = n == SIZES[k]

fun intZero(k: String): Boolean {
    if (SIZES[k] == 0) return true
    return false
}

fun intZeroLeft(k: String): Boolean = 0 != SIZES[k]

fun intLit(k: String): Boolean = SIZES[k] == 1

fun longEq(k: String, n: Long): Boolean {
    if (n == LONGS[k]) return true
    return false
}

fun longNe(k: String, n: Long): Boolean = n != LONGS[k]

fun longLit(k: String): Boolean = LONGS[k] != 5L

fun main() {
    val keys = listOf("a", "b", "zz")
    for (k in keys) {
        println("$k: ${intNe(k, 1)} ${intEq(k, 2)} ${intZero(k)} ${intZeroLeft(k)} ${intLit(k)}")
        println("$k: ${longEq(k, 5L)} ${longNe(k, 5L)} ${longLit(k)}")
    }
    for (c in listOf(')', ']', '}', 'x')) {
        println("$c: ${charNe(c, '(')} ${charEq(c, '[')} ${charLitEq(c)} ${charLitNe(c)}")
        println("$c: ${charLitLeft(c)} ${charLocal(c, '(')} ${charLocal(c, '{')}")
    }
    println(charParam(null, '('))
    println(charParam('(', '('))
    println(charParam(')', '('))
}
