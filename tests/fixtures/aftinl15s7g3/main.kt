fun a1(xs: MutableList<List<Int>>): List<Int> = xs.apply { add(listOf(1)) }.flatten()

fun a4(xs: MutableList<Int>): Boolean = xs.apply { add(1) }.isEmpty()

fun a6(xs: MutableList<Int>): ArrayList<Int> = ArrayList(xs.apply { add(1) }.size)

fun a7(xs: MutableList<Int>): Int = xs.apply { add(1) }.size

fun main() {
    println(a1(mutableListOf(listOf(2))))
    println(a4(mutableListOf(1)))
    println(a6(mutableListOf(1)))
    println(a7(mutableListOf(1)))
}
