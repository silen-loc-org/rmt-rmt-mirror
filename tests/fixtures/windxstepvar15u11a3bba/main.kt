fun param(n: Int, m: Int) {
    for ((i, v) in (n..m step 2).withIndex()) println(i + v)
}

fun localVal(n: Int) {
    val m = n + 7
    for ((i, v) in (n..m step 3).withIndex()) println(i + v)
}

fun localVar(n: Int) {
    var m = n + 7
    for ((i, v) in (n..m step 3).withIndex()) println(i + v)
}

fun downTo(n: Int, m: Int) {
    for ((i, v) in (n downTo m step 2).withIndex()) println(i + v)
}

fun downToVar(n: Int) {
    var m = 1
    for ((i, v) in (n downTo m step 3).withIndex()) println(i + v)
}

fun plusOne(n: Int, m: Int) {
    for ((i, v) in (n..m + 1 step 2).withIndex()) println(i + v)
}

fun main() {
    param(1, 9)
    localVal(1)
    localVar(1)
    downTo(9, 1)
    downToVar(9)
    plusOne(1, 3)
}
