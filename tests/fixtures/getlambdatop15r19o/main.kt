var top = 2
    get() {
        val r = run { field + 1 }
        return r
    }

class Box {
    val w: Int = 3
        get() = run { field + 3 }
    val q: Int = 4
        get() {
            val k = let { it.w + field }
            return k
        }
}

fun main() {
    println(top)
    println(Box().w)
    println(Box().q)
}
