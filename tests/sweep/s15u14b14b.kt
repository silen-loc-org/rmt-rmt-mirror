fun sw(s: String): Int = when {
    s == "Aa" -> 1
    s == "BB" -> 2
    s == "x" || s == "yy" -> 3
    else -> 0
}

fun stmt(s: String) {
    when {
        s == "Aa" -> println("a")
        s == "BB" -> println("b")
        s == "x" -> println("x")
        else -> println("other")
    }
}

fun noElse(s: String): String {
    var r = "none"
    when {
        s == "Aa" -> r = "first"
        s == "BB" -> r = "second"
        s == "x" -> r = "third"
    }
    return r
}

fun main() {
    for (s in listOf("Aa", "BB", "x", "yy", "q")) {
        println(sw(s))
        stmt(s)
    }
    println(noElse("BB"))
    println(noElse("Aa"))
    println(noElse("x"))
}
