package p

class Holder private constructor(val m: Map<String, Int>) {

    companion object {
        val standard: Holder = Holder(mapOf("a" to 1))
        private val lazyOne: Holder by lazy { Holder(mapOf("b" to 2)) }

        operator fun invoke(extra: Map<String, Int> = emptyMap()): Holder =
            if (extra.isEmpty()) lazyOne else Holder(standard.m + extra)
    }
}
