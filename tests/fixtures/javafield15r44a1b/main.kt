import java.awt.Point
class Q : Point(3, 4) {
    fun inc() { x++ }
    fun dec(): Int = --y
}
fun f(p: Point) { p.x++ }
fun g(p: Point): Int { return p.y-- }
fun h(p: Point): Int { return ++p.x }
fun k(p: Point): Int { val v = p.y++; return v + p.y }
fun main() {
    val p = Point(1, 2)
    f(p); println(g(p)); println(h(p)); println(k(p)); println(p.x); println(p.y)
    val q = Q(); q.inc(); println(q.dec()); println(q.x); println(q.y)
}
