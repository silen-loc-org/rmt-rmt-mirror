fun g(): Int = 4

fun param(n: Int, m: Int) {
    for ((i, v) in (n..m).withIndex()) println("p $i $v")
}

fun localVal(n: Int) {
    val m = n + 2
    for ((i, v) in (n..m).withIndex()) println("l $i $v")
}

fun localVar(n: Int) {
    var m = n + 2
    for ((i, v) in (n..m).withIndex()) {
        println("v $i $v")
        m = 0
    }
}

fun downVar(n: Int, m0: Int) {
    var m = m0
    for ((i, v) in (n downTo m).withIndex()) println("d $i $v")
}

fun untilVar(n: Int, m0: Int) {
    var m = m0
    for ((i, v) in (n until m).withIndex()) println("u $i $v")
}

fun sized(list: List<Int>) {
    for ((i, v) in (0 until list.size).withIndex()) println("s $i $v")
}

fun callLast(n: Int) {
    for ((i, v) in (n..g()).withIndex()) println("c $i $v")
}

fun main() {
    param(1, 3)
    localVal(1)
    localVar(1)
    downVar(3, 1)
    untilVar(1, 3)
    sized(listOf(5, 6, 7))
    callLast(2)
}
