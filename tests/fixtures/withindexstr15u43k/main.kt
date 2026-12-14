fun countSpaces(s: String): Int {
    var n = 0
    for ((i, c) in s.withIndex()) {
        if (c == ' ') n += i
    }
    return n
}

fun firstUpper(s: String): Int {
    for ((i, c) in s.withIndex()) if (c.isUpperCase()) return i
    return -1
}

fun countChars(cs: CharSequence): Int {
    var k = 0
    for ((i, c) in cs.withIndex()) if (c == 'b') k += i
    return k
}

fun main() {
    println(countSpaces("a b c"))
    println(firstUpper("abC"))
    println(countChars("abcb"))
    val t = "xyz"
    for ((j, ch) in t.withIndex()) println("$j$ch")
}
