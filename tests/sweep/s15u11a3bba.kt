fun up(n: Int, m: Int) {
    for ((i, v) in (n..m step 2).withIndex()) {
        println("up $i $v")
    }
}

fun down(n: Int, m: Int) {
    for ((i, v) in (n downTo m step 3).withIndex()) {
        if (i == 3) continue
        println("down $i $v")
    }
}

fun varLast(n: Int) {
    var m = n + 6
    for ((i, v) in (n..m step 4).withIndex()) {
        if (v == 3) break
        println("var $i $v")
    }
}

fun exprLast(n: Int) {
    for ((i, v) in (n..n + 5 step 2).withIndex()) {
        println("expr $i $v")
    }
}

fun main() {
    up(1, 9)
    down(10, 0)
    varLast(1)
    exprLast(2)
    up(5, 4)
}
