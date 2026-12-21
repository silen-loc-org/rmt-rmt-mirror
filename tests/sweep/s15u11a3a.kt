fun span(n: Int, m: Int) {
    for ((i, _) in (n..m).withIndex()) {
        println("span i=$i")
    }
    for ((_, v) in (n..m step 2).withIndex()) {
        if (v == 4) continue
        println("span v=$v")
    }
}

fun main() {
    for ((i, _) in (3..5).withIndex()) {
        println("i=$i")
    }
    for ((_, v) in (3..5).withIndex()) {
        println("v=$v")
    }
    for ((i, _) in (3 until 6).withIndex()) {
        if (i == 1) break
        println("until i=$i")
    }
    for ((_, v) in (5 downTo 3).withIndex()) {
        println("down v=$v")
    }
    for ((_, v) in (1..9 step 3).withIndex()) {
        println("step v=$v")
    }
    for ((i, _) in (9 downTo 1 step 2).withIndex()) {
        println("step i=$i")
    }
    span(1, 6)
}
