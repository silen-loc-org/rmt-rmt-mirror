fun ret(a: Int): Int {
    return a.run { this * 2 }
}

fun retChar(c: Char): Int {
    return c.run { this.code + 1 }
}

fun retLong(a: Long): Long {
    return a.run { this - 1L }
}

fun retDouble(a: Double): Double {
    return a.run { this / 2.0 }
}

fun retBool(a: Int): Boolean {
    return a.run { this % 2 == 0 }
}

fun retStr(a: Int): String {
    return a.run { "v=$this" }
}

fun main() {
    val a = 7
    println(ret(a))
    println(retChar('b'))
    println(retLong(10L))
    println(retDouble(5.0))
    println(retBool(a))
    println(retStr(a))
    println(a.run { this + 1 })
    println(5.run { this * 3 })
    println('c'.run { this.code })
}
