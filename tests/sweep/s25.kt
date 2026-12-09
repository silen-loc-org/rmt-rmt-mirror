fun main() { var s = ""; for (i in 1..3) { for (j in 1..3) { if (j == 2) continue; s += "$i$j " } }; println(s) }
