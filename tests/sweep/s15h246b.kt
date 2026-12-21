// `getOrElse`, `getOrDefault` and `getOrNull` of a failed `Result` inside an inline lambda (`forEach`, `run`):
// the lambda's `-1` is boxed and read back as an `Int` where it joins (row 15h246b).
fun main() {
    listOf("a", "b").forEach { s ->
        val x = Result.failure<Int>(IllegalStateException(s)).getOrElse { -1 }
        println("$x")
    }
    run {
        val x = Result.failure<Int>(IllegalStateException("e")).getOrElse { -1 }
        println("$x")
    }
    listOf("c").forEach { s ->
        println("$s -> ${Result.failure<Int>(IllegalStateException(s)).getOrElse { -2 }} ok")
    }
    listOf("d").forEach { s ->
        val y = Result.success(3).getOrElse { -1 }
        val z = Result.failure<Int>(IllegalStateException(s)).getOrDefault(-3)
        val w = Result.failure<Int>(IllegalStateException(s)).getOrNull()
        println("$y $z $w")
    }
}
