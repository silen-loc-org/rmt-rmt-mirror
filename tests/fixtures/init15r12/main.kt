class Sized(val width: Int, height: Int) {
    val area: Int = width * height
    val label: String = "area=" + area
}

fun main() {
    println(Sized(2, 3).label)
}
