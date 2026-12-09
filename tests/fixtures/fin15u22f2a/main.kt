fun boxed(n: Int): Int? {
    try {
        if (n > 0) return n
        println("body")
    } finally {
        println("fin")
    }
    return null
}

fun fromList(l: List<String>): String {
    try {
        if (l.isEmpty()) return "none"
        return l[0]
    } finally {
        println("fin2")
    }
}

fun longs(n: Int): Long? {
    try {
        if (n > 0) return n.toLong()
    } finally {
        println("fin3")
    }
    return null
}

fun anyOf(n: Int): Any {
    try {
        if (n > 0) return "s"
        return n
    } finally {
        println("fin4")
    }
}

fun main() {
    println(boxed(2))
    println(fromList(listOf()))
    println(fromList(listOf("x")))
    println(longs(1))
    println(anyOf(0))
}
