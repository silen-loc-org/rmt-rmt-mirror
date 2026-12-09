class Box { var y = 0; get() = field; set(v) { field = v + 1 } }
class Lone { val x: Int get() = 7 }
fun main() {
    val b = Box()
    b.y = 4
    println(b.y)
    println(Lone().x)
}
