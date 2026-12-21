fun main() {
    for ((i, _) in (1..9 step 3).withIndex()) {
        println(i)
    }
    for ((_, v) in (1..9 step 3).withIndex()) {
        println(v)
    }
    for ((_, v) in (9 downTo 1 step 2).withIndex()) {
        println("v=$v")
    }
}
