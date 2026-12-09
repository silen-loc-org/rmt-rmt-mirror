fun check(p: Pair<Int, String?>, q: Pair<Int, String?>, list: List<Pair<Int, String?>>): Boolean {
    val a = p.first == 1
    val b = p.first != 0
    val c = p.first == q.first
    val d = p.first > 1
    val e = p.second == "a"
    val f = list.find { it.first == 1 }
    return a && b && c && d && e && f != null
}

fun checkLong(p: Pair<Long, Int>): Boolean {
    return p.first == 1L && p.second == 2
}

fun main() {
    val p = Pair(1, "a")
    println(check(p, p, listOf(p)))
    println(checkLong(Pair(1L, 2)))
}
