fun a2(xs: MutableList<Int>): List<Int> = xs.apply { add(1) }.plus(2)

fun a3(xs: MutableList<Int>): Int = xs.apply { add(1) }.indexOf(1)

fun a5(xs: MutableList<String>): String = xs.apply { add("q") }.joinToString(",")

fun b5(xs: MutableList<Int>, n: Int): Int = xs.apply { add(1) }.indexOf(n)

fun main() {
    println(a2(mutableListOf(1)))
    println(a3(mutableListOf(1)))
    println(a5(mutableListOf("p")))
    println(b5(mutableListOf(1), 1))
}
