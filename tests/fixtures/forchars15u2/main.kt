fun main() {
    val sb = StringBuilder()
    for (c in "hello") sb.append(c.uppercaseChar())
    println(sb)
}

fun count(s: String): Int {
    var n = 0
    for (c in s) {
        if (c == 'l') n += 1
    }
    return n
}

fun copy(cs: CharSequence): String {
    val out = StringBuilder()
    for (c in cs) out.append(c)
    return out.toString()
}

fun upper(b: StringBuilder): String {
    var out = ""
    for (c in b) out = out + c.uppercaseChar()
    return out
}

fun nullable(s: String?): Int {
    var n = 0
    if (s != null) {
        for (c in s) n += c.code
    }
    return n
}

fun main2() {
    println(count("hello world"))
    println(copy("abc"))
    println(upper(StringBuilder("xy")))
    println(nullable("ab"))
}
