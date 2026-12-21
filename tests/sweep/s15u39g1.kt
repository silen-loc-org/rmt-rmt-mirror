fun <T> id(x: T): T = x

fun a1(l: java.util.ArrayList<Int>): Any = listOf(id(l.get(0)), 2)

fun a2(l: java.util.ArrayList<Int>): Any = arrayOf(l.get(0), 2)

fun a3(l: java.util.ArrayList<Int>): Any = java.util.Arrays.asList(l.get(0), 2)

fun a4(l: java.util.ArrayList<Int>): Any = setOf(l.get(0), 3)

fun a5(l: java.util.ArrayList<Int>): Any = String.format("%d %d", l.get(0), 2)

fun a6(l: java.util.ArrayList<Int>): Any = listOf<Any>(l.get(0))

fun a7(l: java.util.ArrayList<Int>): Any = mutableListOf(l.get(0), l.get(0))

fun a8(l: java.util.ArrayList<Int>): Any {
    val x = l.get(0)
    return listOf(x, 5)
}

fun main() {
    val l = java.util.ArrayList<Int>()
    l.add(7)
    println(a1(l))
    println(a2(l).toString())
    println(a3(l))
    println(a4(l))
    println(a5(l))
    println(a6(l))
    println(a7(l))
    println(a8(l))
}
