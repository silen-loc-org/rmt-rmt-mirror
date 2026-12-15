class I : ArrayList<Int>()

fun pGet(i: I) = i.get(0)
fun pSet(i: I) = i.set(0, 1)
fun pLocal(i: I): Int {
    val x = i.get(0)
    return x + 1
}
fun pNullable(i: I): Int? {
    val y: Int? = i.get(0)
    return y
}
fun pSum(i: I): Int {
    val s = pSet(i)
    return pGet(i) * 10 + s
}
fun pArray(a: ArrayList<Int>): Int {
    val x = a.get(0)
    return x * 2
}

fun main() {
    val i = I()
    i.add(3)
    i.add(4)
    println(pGet(i))
    println(pSet(i))
    println(pLocal(i))
    println(pNullable(i))
    println(pSum(i))
    println(pArray(i))
    println(i.size)
}
