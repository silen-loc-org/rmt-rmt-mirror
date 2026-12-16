fun main() {
    val flag = true
    val r = if (flag) with("abc") { length } else 0
    println(r)
    val t = with("xy") { toString() }
    println(t.length)
}
