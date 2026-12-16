fun twice(a: Int): Int {
    println(a.let { it + 1 })
    val s = a.run { this + 100 }
    println(s)
    println(a.let { it * 2 })
    return a.run { this + 3 }
}

fun main() {
    val a = 4
    println(twice(a))
    println(a.let { it - 1 })
    val t = a.run { this + 2 }
    println(t)
}
