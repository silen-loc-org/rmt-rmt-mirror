interface Shape {
    fun area(): Int
    val name: String
}

class Rect(val w: Int, val h: Int) : Shape {
    override fun area(): Int = w * h
    override val name: String = "rect"
}

fun makeShape(side: Int): Shape = Rect(side, side)

class Square(side: Int) : Shape by makeShape(side) {
    val label = "sq"
    fun describe(): String = "$label ${area()}"
}

fun main() {
    val s = Square(3)
    println(s.describe())
    println(s.name)
}
