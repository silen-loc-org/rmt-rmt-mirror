fun copy(cs: CharSequence): String {
    val out = StringBuilder()
    for (c in cs) out.append(c)
    return out.toString()
}

fun countL(s: String?): Int {
    var n = 0
    if (s != null) {
        for (c in s) if (c == 'l') n += 1
    }
    return n
}

fun upperBuilder(b: StringBuilder): Int {
    var n = 0
    for (c in b) n += c.uppercaseChar().code
    return n
}

fun fromCall(s: String): Int {
    var n = 0
    for (c in s.trim()) n += c.code
    return n
}

fun main() {
    val sb = StringBuilder()
    for (c in "hello") sb.append(c.uppercaseChar())
    println(sb)
    println(copy("abc"))
    println(countL("hello world"))
    println(upperBuilder(StringBuilder("xy")))
    println(fromCall("  ab  "))
}
