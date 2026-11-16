interface Named {
    fun name(): String
}

interface Both : (String) -> Int, Named

fun main() {
    println("ok")
}
