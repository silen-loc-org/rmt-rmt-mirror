fun main() { val s = "Hello"; var out = ""; for (i in s.indices.reversed()) out += s[i]; println(out); println(s.count { it.isUpperCase() }) }
