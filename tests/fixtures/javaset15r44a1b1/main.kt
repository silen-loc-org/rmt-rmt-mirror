import java.awt.Point
class Q : Point(3, 4) {
    fun set(v: Int) { y = v }
    fun bump() { this.y += 2 }
}
fun f(p: Point) { p.y = 5 }
fun g(p: Point, v: Int) { p.y = v }
fun h(p: Point) { p.y += 0 }
fun k(p: Point, v: Int) { p.x += v }
fun main() {
    val p = Point(1, 2)
    f(p); g(p, 7); h(p); k(p, 3)
    println(p.x); println(p.y)
    val q = Q(); q.set(9); q.bump()
    println(q.x); println(q.y)
}
