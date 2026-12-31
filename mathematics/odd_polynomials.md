# Odd polynomials and their fibres

One nice thing about looking for preperiodic points of an odd polynomial is that whenever we find an arrow $a\mapsto b$ we get $-a\mapsto-b$ for free. In degree 15 it was worth giving up a little of this symmetry. Adding 2 to an odd polynomial gave us **25 rational preperiodic points**, improving our previous example by one.

The other examples here tie the counts we already had, but have rather different functional graphs. As in the [even reflection construction](even_reflection_construction.md), all counts include infinity. The graphs were checked with `adyn`. There are [plain text versions](#plain-text-polynomials) of all four polynomials at the end.

## Degree 15 with 25 points

The idea was to find an odd polynomial $G$ taking the same nonzero value at nine rational inputs. Their negatives would then give us another nine inputs, and we could try to arrange a few rational zeros as well.

To get five zeros straight away, write

$$
G(x)=-\frac{x(x^2-1)(x^2-4)R(x^2)}{99383251968000},
$$

where $R$ is a monic quintic. The example we found has

$$
\begin{aligned}
R(Y)={}&Y^5-1395Y^4+755223Y^3\\
&-197282905Y^2+24698489076Y\\
&-1175868187200.
\end{aligned}
$$

One way to search for this is to absorb the scale factor into a polynomial $S$ of degree at most five. To make $x(x^2-1)(x^2-4)S(x^2)$ take the value 1 at $a$, we need

$$
S(a^2)=\frac{1}{a(a^2-1)(a^2-4)}.
$$

Six inputs with distinct squares determine $S$ by interpolation. The interesting part is finding three more that agree with it. In the scaling above, $G(a)=17$ for every member of

$$
A=\{5,11,15,17,19,-12,-14,-18,-20\}.
$$

So $G$ itself already gives us 24 points. In fact $17\in A$, $-17\in -A$ and zero is fixed.

Now put

$$
f(x)=2+G(x).
$$

Why 2? We still have $19\in A$ and $-15\in -A$, and 2 is one of the five zeros of $G$. So each of the three fibres still maps to one of its own members. The bonus is that $G(-4)=-6$, making $-4$ a fourth fixed point of $f$.

| Inputs | Image under $f$ | Number of inputs |
| --- | ---: | ---: |
| $A$ | 19 | 9 |
| $-A$ | −15 | 9 |
| $-2,-1,0,1,2$ | 2 | 5 |
| $-4$ | −4 | 1 |

These are all 24 finite rational preperiodic points. Every one is either fixed or just one step from a fixed point.

![Degree 15 with four finite fixed points and twenty immediate preimages](../figures/odd_d15.svg)

## Degree 9 as a composition of two cubics

There is another way of making several points have the same image. Start with the same norm that occurs in the [degree-seven construction](degree_seven.md). If $a^2+ab+b^2=N$, then

$$
(x-a)(x-b)(x+a+b)=x^3-Nx+ab(a+b).
$$

So the cubic $H(x)=x^3-Nx$ takes the value $-ab(a+b)$ at all three of $a,b,-a-b$. Negating these gives a second completely split fibre.

For $N=85729$ we can use three representations at once. The last column is what we'd like the outer cubic $P$ to do with the common value in the middle column.

| Inputs | Value of $H$ | Desired value of $P(H(x))$ |
| --- | ---: | ---: |
| $75,248,-323$ | −6007800 | 248 |
| $93,235,-328$ | −7168440 | 93 |
| $128,207,-335$ | −8876160 | −335 |

An odd cubic $P(z)=uz^3+wz$ has just two coefficients to play with. If we want $P(h)=y$, then

$$
\frac yh=uh^2+w.
$$

Thus we need three points $(h^2,y/h)$ on a line. We can choose any of the three inputs in each row for $y$, and the choices in the table happen to work. This gives

$$
f(x)=\frac{H(x)\big(H(x)^2-58395704385600\big)}
{540267004892160000}.
$$

We now have six triples, each mapping to one of its own members. Together with zero and infinity this gives exactly 20 points. Replacing $f$ by $-f$ pairs up the six nonzero fixed points into three two-cycles.

![Degree nine with six triples, zero and infinity](../figures/cubic_d9.svg)

## Making all the fixed points rational

For the last two examples we prescribe the roots of $f(x)-x$. Take

$$
f(x)=x+\lambda x\prod_{a\in S}(x^2-a^2)
$$

with $S$ a set of distinct positive rationals and $\lambda\ne0$. This fixes zero and every $\pm a$ with $a\in S$. As in the even case we have as many finite fixed points as the degree allows. Here their negatives are already fixed, so we have to look elsewhere for the extra points.

One way to do this is to choose an additional input $u$ and a desired image $v$. Provided $u$ isn't already fixed, this determines

$$
\lambda=\frac{v-u}{u\prod_{a\in S}(u^2-a^2)}.
$$

We can then look for several choices giving the same $\lambda$. Allowing $v=-u$ also lets us pick up two-cycles.

### Degree 5 with 16 points

Take

$$
\begin{aligned}
f(x)&=x+\frac{x(x^2-121)(x^2-529)}{20160}\\
&=\frac{x^5-650x^3+84169x}{20160}.
\end{aligned}
$$

The five fixed points are $0,\pm11,\pm23$. What I like about this example is that $f(x)+x$ splits as well,

$$
f(x)+x=\frac{x(x^2-289)(x^2-361)}{20160}.
$$

So we also have the two-cycles $17\leftrightarrow-17$ and $19\leftrightarrow-19$. Finally $5$ and $9$ map to $17$, and $7$ maps to $19$. Their negatives give the remaining three points.

![Quintic with five finite fixed points and two two-cycles](../figures/odd_d5.svg)

### Degree 9 with 20 points

This time take

$$
f(x)=x-\frac{x(x^2-19^2)(x^2-23^2)(x^2-27^2)(x^2-31^2)}
{11070259200}.
$$

In addition to the nine fixed points we get

$$
3\mapsto-31,\qquad 13,33\mapsto-23,\qquad 21,25\mapsto23.
$$

Negating these arrows gives five more. This gives the same total as the composition of cubics, with nine finite fixed points instead of seven.

![Degree nine with nine finite fixed points and ten immediate preimages](../figures/fixed_d9.svg)

## Plain text polynomials

### Degree 15

```text
(-x^15+1400*x^13-762202*x^11+201064600*x^9-25687924493*x^7+1300149764200*x^5-5978134892304*x^3+4703472748800*x+198766503936000)/99383251968000
```

### Degree 9, cubic composition

```text
(x^9-257187*x^7+22048384323*x^5-688457684261089*x^3+5006205341273102400*x)/540267004892160000
```

### Degree 5

```text
(x^5-650*x^3+84169*x)/20160
```

### Degree 9, nine finite fixed points

```text
(-x^9+2580*x^7-2395638*x^5+946244020*x^3-122716702161*x)/11070259200
```
