fun size(xs: MutableList<Int>): Int {
    return xs.apply { add(1) }.size
}

fun main() {
    println(size(mutableListOf(2)))
}
