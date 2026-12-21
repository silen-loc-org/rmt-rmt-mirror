fun <T> id(x: T): T = x

fun listOfGet(l: java.util.ArrayList<Int>): Any = listOf(l.get(0))

fun idGet(l: java.util.ArrayList<Int>): Any = id(l.get(0))

fun printIdGet(l: java.util.ArrayList<Int>) {
    println(id(l.get(0)))
}

fun idGetLocal(l: java.util.ArrayList<Int>): Any {
    val r = id(l.get(0))
    return r
}

fun main() {
    val l = java.util.ArrayList<Int>()
    l.add(4)
    println(listOfGet(l))
    println(idGet(l))
    printIdGet(l)
    println(idGetLocal(l))
}
