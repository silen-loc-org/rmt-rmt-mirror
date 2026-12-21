class C {
    fun fn(k: Int): Int {
        class Local(val n: Int) {
            fun next(): Int = n + 1
        }
        return Local(k).next()
    }
}

fun main() {
    println(C().fn(3))
}
