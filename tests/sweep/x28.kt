fun main() { val c = 'm'; val kind = when (c) { in 'a'..'f' -> "low"; in 'g'..'p' -> "mid"; else -> "high" }; println(kind); for (ch in 'a'..'e' step 2) print(ch); println() }
