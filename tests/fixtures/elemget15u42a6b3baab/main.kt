fun direct(items: ArrayList<Int>, index: Int): Int = items[index]

fun nullable(items: ArrayList<Int>, index: Int): Int? = items[index]

fun asAny(items: ArrayList<Int>, index: Int): Any = items[index]

fun inferred(items: ArrayList<Int>, index: Int) = items[index]

fun local(items: ArrayList<Int>, index: Int): Int {
    val value = items[index]
    return value + 1
}

fun main() {
    val list = ArrayList<Int>()
    list.add(4)
    list.add(9)
    println(direct(list, 1))
    println(nullable(list, 0))
    println(asAny(list, 0))
    println(inferred(list, 1))
    println(local(list, 1))
}
