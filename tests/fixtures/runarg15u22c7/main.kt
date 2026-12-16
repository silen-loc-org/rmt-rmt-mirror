fun ret(a: Int): Int {
    return a.run { this + 1 }
}

fun retLong(a: Long): Long {
    return a.run { this + 1L }
}

fun retStr(a: Int): String {
    return a.run { "s$this" }
}

fun retChar(a: Char): Int {
    return a.run { this.code }
}

fun main() {
    val a = 3
    println(ret(a))
    println(retLong(3L))
    println(retStr(a))
    println(retChar('a'))
    println(a.run { this + 1 })
    println(5.run { this + 1 })
    println("x")
}
