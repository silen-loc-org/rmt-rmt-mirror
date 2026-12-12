interface I {
    companion object {
        val z: Int by lazy { 5 }
    }
}

interface J {
    companion object {
        val s: String by lazy { "hi" }
    }
}

fun main() {
    println(I.z)
    println(J.s)
}
