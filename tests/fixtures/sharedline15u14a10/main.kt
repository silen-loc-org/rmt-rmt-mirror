fun main() {
    var c = 1
    val g = { c += 5 }
    g()
    println(c)
    var s = "a"
    val h = { s += "b" }
    h()
    println(s)
}
