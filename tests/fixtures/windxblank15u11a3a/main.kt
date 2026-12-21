fun main() {
    for ((i, _) in (3..5).withIndex()) {
        println(i)
    }
    for ((_, v) in (3..5).withIndex()) {
        println(v)
    }
    for ((i, _) in (3 until 6).withIndex()) {
        println("$i")
    }
    for ((_, v) in (5 downTo 3).withIndex()) {
        println("v=$v")
    }
}
