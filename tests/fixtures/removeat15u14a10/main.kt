fun main() {
    val xs = mutableListOf<Int>()
    for (i in 1..3) {
        xs.add(i * i)
    }
    xs.removeAt(0)
    println(xs)
}
