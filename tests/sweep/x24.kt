fun main() { val n: Int? = "42".toIntOrNull(); val m: Int? = "x".toIntOrNull(); println((n ?: 0) + (m ?: 0)); println(n?.plus(1)); println(m?.plus(1)) }
