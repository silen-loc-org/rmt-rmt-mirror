fun param(n: Int, m: Int) {
    for ((i, v) in (n..m).withIndex()) println(i + v)
}

fun localVal(n: Int) {
    val m = n + 3
    for ((i, v) in (n..m).withIndex()) println(i + v)
}

fun localVar(n: Int) {
    var m = n + 3
    for ((i, v) in (n..m).withIndex()) println(i + v)
}

fun localValConst(n: Int) {
    val m = 6
    for ((i, v) in (n..m).withIndex()) println(i + v)
}

fun until(n: Int, m: Int) {
    for ((i, v) in (n until m).withIndex()) println(i + v)
}

fun downTo(n: Int, m: Int) {
    for ((i, v) in (n downTo m).withIndex()) println(i + v)
}

fun plusOne(n: Int, m: Int) {
    for ((i, v) in (n..m + 1).withIndex()) println(i + v)
}

fun main() {
    param(1, 3)
    localVal(1)
    localVar(1)
    localValConst(2)
    until(1, 3)
    downTo(3, 1)
    plusOne(1, 3)
}
