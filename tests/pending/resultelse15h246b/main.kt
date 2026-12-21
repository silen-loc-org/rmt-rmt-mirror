fun main() {
    listOf("a").forEach { s ->
        val x = Result.failure<Int>(IllegalStateException(s)).getOrElse { -1 }
        println("$x")
    }
}
