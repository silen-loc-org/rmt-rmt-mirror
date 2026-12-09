class Box {
    var size: Int = 1
        private set
}

fun main() {
    val b = Box()
    val p = Box::size
    println(p.get(b))
    println(b.size)
}
