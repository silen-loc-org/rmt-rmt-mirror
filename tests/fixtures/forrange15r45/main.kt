fun four(): Int = 4

fun untilCall() {
    for (i in 0 until four()) print(i)
}

fun charFrom(c: Char) {
    for (x in c..'z') print(x)
}

fun until(n: Int) {
    for (i in 0 until n) print(i)
}

fun untilConst() {
    for (i in 0 until 10) print(i)
}

fun untilExpr(n: Int) {
    for (i in 0 until n * 2) print(i)
}

fun untilBoundFirst(m: Int, n: Int) {
    for (i in m until n) print(i)
}

fun downTo(n: Int) {
    for (i in n downTo 0) print(i)
}

fun downToConst(n: Int) {
    for (i in 10 downTo n) print(i)
}

fun downToLocal(m: Int, n: Int) {
    for (i in n downTo m) print(i)
}

fun step(n: Int) {
    for (i in 0..n step 2) print(i)
}

fun indicesList(list: List<String>) {
    for (i in list.indices) print(i)
}

fun indicesArray(a: IntArray) {
    for (i in a.indices) print(i)
}

fun sizeBound(list: List<String>) {
    for (i in 0 until list.size) print(i)
}

fun charRange() {
    for (c in 'a'..'z') print(c)
}

fun charUntil() {
    for (c in 'a' until 'z') print(c)
}

fun longRange(n: Int) {
    for (i in 0L..n.toLong()) print(i)
}

fun longUntil(n: Int) {
    for (i in 0L until n.toLong()) print(i)
}

fun longIntUntil(n: Int) {
    for (i in 0L until n) print(i)
}

fun longIntRange(n: Int) {
    for (i in 0L..n) print(i)
}

fun listFloat(c: List<Float>) {
    for (x in c) print(x)
}

fun listShort(c: List<Short>) {
    for (x in c) print(x)
}

fun listByte(c: List<Byte>) {
    for (x in c) print(x)
}

fun listInt() {
    for (x in listOf(1, 2)) print(x)
}

fun listLong(c: List<Long>) {
    for (x in c) print(x)
}

fun listDouble(c: List<Double>) {
    for (x in c) print(x)
}

fun listChar(c: List<Char>) {
    for (x in c) print(x)
}

fun listBool(c: List<Boolean>) {
    for (x in c) print(x)
}

fun main() {
    until(3)
    untilCall()
    charFrom('x')
    untilConst()
    untilExpr(2)
    untilBoundFirst(2, 5)
    downTo(3)
    downToConst(7)
    downToLocal(1, 4)
    step(9)
    indicesList(listOf("a", "b"))
    indicesArray(intArrayOf(4, 5, 6))
    sizeBound(listOf("a"))
    charRange()
    charUntil()
    longRange(2)
    longUntil(3)
    longIntUntil(2)
    longIntRange(1)
    listFloat(listOf(2.5f))
    listShort(listOf<Short>(7))
    listByte(listOf<Byte>(8))
    listInt()
    listLong(listOf(5L))
    listDouble(listOf(1.5))
    listChar(listOf('x', 'y'))
    listBool(listOf(true, false))
}
