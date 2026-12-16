fun main() {
    for ((i, v) in (1..9 step 3).withIndex()) {
        println("up $i $v")
    }
    for ((i, v) in (9 downTo 1 step 2).withIndex()) {
        println("down $i $v")
    }
    for ((i, v) in (1..10 step 4).withIndex()) {
        if (v == 5) continue
        println("cont $i $v")
    }
    for ((i, v) in (10 downTo 0 step 5).withIndex()) {
        if (i == 2) break
        println("brk $i $v")
    }
    val s = 2
    for ((i, v) in (s..8 step 3).withIndex()) {
        println("local $i $v")
    }
    val n = 4
    for ((i, v) in (n..n + 3).withIndex()) {
        if (i == 1) continue
        println("plus $i $v")
    }
}
